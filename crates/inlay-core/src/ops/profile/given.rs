//! Tabs worked out on one ring, given to the same ring elsewhere: in other
//! coordinates, entered at another point, gone round from another end. So
//! the tabs a step lays by spacing as the material first lay stand at the
//! same places of the material after a turn ([`crate::turn::tabs`]), where
//! the cut goes round the other way to climb and comes in elsewhere.

use super::{along_ring, point_at, ring_distance, Bare, Placed};
use crate::geom::{Point, Ring};

/// How many points of a ring are kept to find it by.
const SAMPLES: usize = 32;

/// How far, on the whole, the points kept of a ring may lie from a ring of
/// the tracks for it to be that ring, mm: what offsetting a turned outline
/// leaves otherwise than turning its offset, its arcs' points falling
/// elsewhere, is a few thousandths.
const SAME_RING: f64 = 0.05;

/// The tabs worked out on one outline ring of the tool's track, as they
/// stand: what the same ring is given elsewhere for its tabs to stand there.
#[derive(Debug, Clone, PartialEq)]
pub struct LaidRing {
    /// Points of the ring, [`SAMPLES`] at most, spread along it.
    ring: Vec<Point>,
    /// Of each tab, its middle on the tool's centre line and how long a
    /// stretch of it the tool lifts over, mm.
    tabs: Vec<(Point, f64)>,
    /// Why it has none, if it has none.
    bare: Option<Bare>,
}

impl LaidRing {
    /// Of a ring gone round from its first station, `stations`, with the
    /// tabs `tabs` worked out on it along it from there, or none for `bare`.
    pub(super) fn of(ring: &Ring, stations: &[(Point, f64)], tabs: &[(f64, f64)], bare: Option<Bare>) -> LaidRing {
        let every = ring.len().div_ceil(SAMPLES).max(1);
        LaidRing {
            ring: ring.iter().step_by(every).copied().collect(),
            tabs: tabs
                .iter()
                .map(|&(a, b)| (point_at(stations, (a + b) / 2.0), b - a))
                .collect(),
            bare,
        }
    }

    /// The same, every point taken by `to`, which keeps lengths: a turn of
    /// the material, or a move onto a board.
    pub fn mapped(&self, to: impl Fn(Point) -> Point) -> LaidRing {
        LaidRing {
            ring: self.ring.iter().map(|q| to(*q)).collect(),
            tabs: self.tabs.iter().map(|&(q, long)| (to(q), long)).collect(),
            bare: self.bare,
        }
    }

    /// Why it has none, if it has none.
    pub(super) fn bare(&self) -> Option<Bare> {
        self.bare
    }

    /// Its tabs on the same ring gone round from another first station,
    /// `first`, either way round: each as long as it was, its middle at the
    /// point of the ring nearest its own, from where it starts to where it
    /// ends further on, the first in `0..length`, in order and worked out.
    /// True as well where it has none as nothing between them was as wide
    /// as the tool.
    pub(super) fn planned(&self, first: &[(Point, f64)]) -> (Vec<(f64, f64, bool)>, bool) {
        let length = first.last().map_or(0.0, |s| s.1);
        if length <= 0.0 || self.bare == Some(Bare::Crowded) {
            return (Vec::new(), self.bare == Some(Bare::Crowded));
        }
        let mut tabs: Vec<(f64, f64, bool)> = self
            .tabs
            .iter()
            .map(|&(q, long)| {
                let middle = along_ring(first, q).0;
                let from = (middle - long / 2.0).rem_euclid(length);
                (from, from + long, false)
            })
            .collect();
        tabs.sort_by(|a, b| a.0.total_cmp(&b.0));
        (tabs, false)
    }
}

/// Gives each outline ring of the tracks, `outlines`, the one of `given`
/// that lies along it, if one does: the nearest first, each ring one.
pub(super) fn assign(given: &[LaidRing], outlines: &[((usize, usize), &Ring)], mine: &mut [Vec<Placed>]) {
    let mut near: Vec<(f64, usize, (usize, usize))> = Vec::new();
    for (k, laid) in given.iter().enumerate().filter(|(_, laid)| !laid.ring.is_empty()) {
        let best = outlines
            .iter()
            .map(|(at, ring)| {
                let mean = laid.ring.iter().map(|q| ring_distance(ring, *q)).sum::<f64>() / laid.ring.len() as f64;
                (mean, *at)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((mean, at)) = best.filter(|(mean, _)| *mean <= SAME_RING) {
            near.push((mean, k, at));
        }
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    for (_, k, (i, j)) in near {
        let here = &mut mine[i][j];
        if here.given.is_none() {
            here.given = Some(vec![given[k].clone()]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use crate::geom::distance;

    fn params() -> ProfileParams {
        ProfileParams {
            tool_diameter: 3.0,
            depth: 6.0,
            start: 0.0,
            stepdown: 2.0,
            feed: 600.0,
            plunge: 100.0,
            tabs: Some(Tabs { height: 1.0, width: 4.0, spacing: 25.0 }),
            ramp: 0.2,
            finish: 0.0,
        }
    }

    /// The middle of each stretch the tool lifts over.
    fn middles(report: &ProfileReport) -> Vec<Point> {
        report
            .tabs_lifted
            .iter()
            .map(|line| {
                let long: f64 = line.windows(2).map(|w| distance(w[0], w[1])).sum();
                let stations: Vec<(Point, f64)> = line
                    .iter()
                    .scan((None, 0.0), |(last, along), q| {
                        *along += last.map_or(0.0, |l: Point| distance(l, *q));
                        *last = Some(*q);
                        Some((*q, *along))
                    })
                    .collect();
                point_at(&stations, long / 2.0)
            })
            .collect()
    }

    /// An L of no symmetry, and a square too short for tabs, as tracks: the
    /// tabs worked out on them, mirrored with their tracks, each track
    /// wound as before, and given to the mirrored tracks, stand at the
    /// mirror of each, as long, worked out and not put by hand; the square
    /// is left without for being short, as it was.
    #[test]
    fn tabs_given_to_a_mirrored_ring_stand_where_they_were_laid() {
        let l: Ring = vec![[0.0, 0.0], [30.0, 0.0], [30.0, 8.0], [8.0, 8.0], [8.0, 40.0], [0.0, 40.0]];
        let square: Ring = vec![[40.0, 30.0], [43.0, 30.0], [43.0, 33.0], [40.0, 33.0]];
        let mirror = |q: Point| [80.0 - q[0], q[1]];
        let mirrored = |ring: &Ring| -> Ring { ring.iter().rev().map(|q| mirror(*q)).collect() };
        let tracks = |rings: [Ring; 2]| rings.map(|r| vec![Region::new(r)]).to_vec();
        let p = params();
        let first = follow_with(&mut PathBuilder::new(5.0), &tracks([l.clone(), square.clone()]), None, &p, &Placed::default());
        assert_eq!(first.laid.len(), 2);
        assert_eq!(first.short, vec![false, true]);
        let given: Vec<LaidRing> = first.laid.iter().map(|ring| ring.mapped(mirror)).collect();
        let placed = Placed::default().with_given(Some(given));
        let turned = follow_with(&mut PathBuilder::new(5.0), &tracks([mirrored(&l), mirrored(&square)]), None, &p, &placed);
        let (was, now) = (middles(&first), middles(&turned));
        assert!(was.len() >= 3 && was.len() == now.len(), "{was:?} {now:?}");
        for q in was.iter().map(|q| mirror(*q)) {
            assert!(now.iter().any(|m| distance(*m, q) < 1e-6), "no tab at {q:?}: {now:?}");
        }
        assert_eq!(turned.tabs, first.tabs);
        assert_eq!(turned.short, first.short);
        assert!(turned.tabs_placed.iter().all(|by_hand| !by_hand));
        assert_eq!((turned.placed_lost, turned.free_lost, turned.kept_free, turned.crowded), (0, 0, 0, 0));
        // By hand, nothing is given.
        let by_hand = Placed::by_hand(vec![[20.0, 0.0]]).with_given(Some(first.laid.clone()));
        assert_eq!(by_hand.given, None);
    }
}
