//! Tabs worked out on one ring, given to the same ring elsewhere: in other
//! coordinates, entered at another point, gone round from another end. So
//! the tabs a step lays by spacing as the material first lay stand at the
//! same places of the material after a turn ([`crate::turn::tabs`]), where
//! the cut goes round the other way to climb and comes in elsewhere.

use super::{along_ring, point_at, ring_distance, Bare, Placed};
use crate::geom::{distance, Point, Ring};

/// How many points of a ring are kept to find it by, spread evenly along
/// it.
const SAMPLES: usize = 64;

/// How far every point kept of a ring may lie from a ring of the tracks
/// for it to be that ring, the farthest too, mm: what offsetting a turned
/// outline leaves otherwise than turning its offset, its arcs' points
/// falling elsewhere, is a few thousandths.
const SAME_RING: f64 = 0.05;

/// How much longer or shorter than a ring a ring of the tracks may be and
/// still be that ring: mm, and a share of the ring's length.
const SAME_LENGTH: (f64, f64) = (0.1, 0.005);

// A ring is found by the points kept of it, not by the whole of it: each of
// them is to lie within `SAME_RING` of the ring of the tracks, and the two
// are to be as long within `SAME_LENGTH`. The farthest point is held to the
// tolerance and not the mean: a mean of 0.05 mm over the points kept lets
// one of them stand a few millimetres off, where a stretch of the ring runs
// elsewhere. The points are spread evenly by length and not taken every so
// many of its vertices: a track's arcs have many vertices and its straight
// sides two, so that vertices taken by count fall in the arcs and leave
// whole sides unseen. What can still be mistaken: a ring of the tracks that
// passes within `SAME_RING` of every point kept, yet leaves the ring
// between two of them, a notch or a bump narrower than the points are
// apart (a 64th of the ring), and is as long within `SAME_LENGTH` all the
// same, as where as much is taken off elsewhere. Rings that lie on each
// other within the tolerance, a shape drawn twice, are told apart only by
// which is nearer: see [`assign`].

/// The tabs worked out on one outline ring of the tool's track, as they
/// stand: what the same ring is given elsewhere for its tabs to stand there.
#[derive(Debug, Clone, PartialEq)]
pub struct LaidRing {
    /// Points of the ring, [`SAMPLES`] of them, spread evenly along it.
    ring: Vec<Point>,
    /// How long the ring is all round, mm.
    length: f64,
    /// Of each tab, its middle on the tool's centre line and how long a
    /// stretch of it the tool lifts over, mm.
    tabs: Vec<(Point, f64)>,
    /// Why it has none, if it has none.
    bare: Option<Bare>,
    /// Of a ring laid with rings given ([`Placed::given`]): which of them,
    /// counted from 0, it was laid from, if any. Of a ring given to an
    /// outline ring, which of those given it is.
    from: Option<usize>,
}

impl LaidRing {
    /// Of a ring gone round from its first station, `stations`, with the
    /// tabs `tabs` worked out on it along it from there, or none for `bare`:
    /// laid from the ring given `from`, if from one.
    pub(super) fn of(stations: &[(Point, f64)], tabs: &[(f64, f64)], bare: Option<Bare>, from: Option<usize>) -> LaidRing {
        let length = stations.last().map_or(0.0, |s| s.1);
        let ring = if length > 0.0 {
            (0..SAMPLES)
                .map(|k| point_at(stations, length * k as f64 / SAMPLES as f64))
                .collect()
        } else {
            Vec::new()
        };
        LaidRing {
            ring,
            length,
            tabs: tabs
                .iter()
                .map(|&(a, b)| (point_at(stations, (a + b) / 2.0), b - a))
                .collect(),
            bare,
            from,
        }
    }

    /// The same, every point taken by `to`, which keeps lengths: a turn of
    /// the material, or a move onto a board.
    pub fn mapped(&self, to: impl Fn(Point) -> Point) -> LaidRing {
        LaidRing {
            ring: self.ring.iter().map(|q| to(*q)).collect(),
            tabs: self.tabs.iter().map(|&(q, long)| (to(q), long)).collect(),
            ..self.clone()
        }
    }

    /// Why it has none, if it has none.
    pub(super) fn bare(&self) -> Option<Bare> {
        self.bare
    }

    /// Of the rings given to the build that laid it, the one it was laid
    /// from, counted from 0: none where its tabs were spaced anew.
    pub fn laid_from(&self) -> Option<usize> {
        self.from
    }

    /// Whether it has tabs.
    pub fn has_tabs(&self) -> bool {
        !self.tabs.is_empty()
    }

    /// Whether a build given the rings `given` ([`Placed::given`]), which
    /// laid the rings `laid`, spaced any of its tabs anew: a ring with tabs
    /// was laid from none of those given, or one given that had tabs went
    /// to no ring.
    pub fn spaced_anew(given: &[LaidRing], laid: &[LaidRing]) -> bool {
        let anew = laid.iter().any(|ring| ring.has_tabs() && ring.from.is_none());
        let lost = given
            .iter()
            .enumerate()
            .any(|(k, ring)| ring.has_tabs() && !laid.iter().any(|l| l.from == Some(k)));
        anew || lost
    }

    /// How far its farthest point kept lies from `ring`, a ring of the
    /// tracks `length` long, where it is that ring: none where it is not.
    fn off(&self, ring: &Ring, length: f64) -> Option<f64> {
        if self.ring.is_empty() || (length - self.length).abs() > SAME_LENGTH.0 + SAME_LENGTH.1 * self.length {
            return None;
        }
        let mut farthest: f64 = 0.0;
        for q in &self.ring {
            farthest = farthest.max(ring_distance(ring, *q));
            if farthest > SAME_RING {
                return None;
            }
        }
        Some(farthest)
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

/// Gives outline rings of the tracks, `outlines`, the rings of `given` that
/// lie along them, one to one: of every pair of a ring given and an outline
/// ring that lie along each other, the nearer first, and of pairs as near,
/// the ring given first and then the outline first; a pair of which either
/// is taken already is passed over. So a ring given whose nearest outline
/// went to another takes the next nearest it lies along, as where a shape
/// is drawn twice. An outline ring given none, and a ring given that went
/// to none, are seen in what was laid ([`LaidRing::spaced_anew`]).
pub(super) fn assign(given: &[LaidRing], outlines: &[((usize, usize), &Ring)], mine: &mut [Vec<Placed>]) {
    let lengths: Vec<f64> = outlines
        .iter()
        .map(|(_, ring)| (0..ring.len()).map(|k| distance(ring[k], ring[(k + 1) % ring.len()])).sum())
        .collect();
    // The farthest point kept off the outline, the ring given, the outline.
    let mut near: Vec<(f64, usize, usize)> = Vec::new();
    for (k, laid) in given.iter().enumerate() {
        for (o, (_, ring)) in outlines.iter().enumerate() {
            if let Some(off) = laid.off(ring, lengths[o]) {
                near.push((off, k, o));
            }
        }
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    let (mut used, mut taken) = (vec![false; given.len()], vec![false; outlines.len()]);
    for (_, k, o) in near {
        if used[k] || taken[o] {
            continue;
        }
        (used[k], taken[o]) = (true, true);
        let (i, j) = outlines[o].0;
        mine[i][j].given = Some(vec![LaidRing { from: Some(k), ..given[k].clone() }]);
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
        let placed = Placed::default().with_given(Some(given.clone()));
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
        // Each ring was laid from its own, and nothing is spaced anew.
        let from: Vec<Option<usize>> = turned.laid.iter().map(LaidRing::laid_from).collect();
        assert_eq!(from, vec![Some(0), Some(1)]);
        assert!(!LaidRing::spaced_anew(&given, &turned.laid));
        assert!(first.laid.iter().all(|ring| ring.laid_from().is_none()));
        // By hand, nothing is given.
        let by_hand = Placed::by_hand(vec![[20.0, 0.0]]).with_given(Some(first.laid.clone()));
        assert_eq!(by_hand.given, None);
    }

    fn l() -> Ring {
        vec![[0.0, 0.0], [30.0, 0.0], [30.0, 8.0], [8.0, 8.0], [8.0, 40.0], [0.0, 40.0]]
    }

    fn pentagon() -> Ring {
        vec![[39.0, 30.0], [60.0, 29.5], [57.0, 37.0], [46.0, 38.0], [37.0, 35.0]]
    }

    fn mirror(q: Point) -> Point {
        [100.0 - q[0], q[1]]
    }

    fn mirrored(ring: &Ring) -> Ring {
        ring.iter().rev().map(|q| mirror(*q)).collect()
    }

    fn tracks(rings: &[Ring]) -> Vec<Vec<Region>> {
        rings.iter().map(|r| vec![Region::new(r.clone())]).collect()
    }

    fn cut(rings: &[Ring], p: &ProfileParams, given: Option<Vec<LaidRing>>) -> ProfileReport {
        follow_with(&mut PathBuilder::new(5.0), &tracks(rings), None, p, &Placed::default().with_given(given))
    }

    /// Of two rings given, the pentagon's lies along no outline, moved 2 mm
    /// off: the mirrored L keeps the tabs it was given where they were, the
    /// pentagon still has tabs, spaced anew, and what was laid says so. No
    /// ring given at all, where tabs are asked for: every ring has its
    /// tabs, all spaced anew, and that is said too; a ring too short for
    /// any, laid from none, says nothing.
    #[test]
    fn a_ring_given_that_lies_along_no_outline_leaves_its_tabs_spaced_anew_and_said() {
        let p = params();
        let first = cut(&[l(), pentagon()], &p, None);
        assert!(first.laid.iter().all(LaidRing::has_tabs), "{:?}", first.tabs);
        let off = |q: Point| [mirror(q)[0] + 2.0, q[1]];
        let given = vec![first.laid[0].mapped(mirror), first.laid[1].mapped(off)];
        let turned = cut(&[mirrored(&l()), mirrored(&pentagon())], &p, Some(given.clone()));
        assert_eq!(turned.tabs[0], first.tabs[0]);
        let anew = cut(&[mirrored(&l()), mirrored(&pentagon())], &p, None);
        assert!(turned.tabs[1] > 0 && turned.tabs[1] == anew.tabs[1], "{:?}", turned.tabs);
        let from: Vec<Option<usize>> = turned.laid.iter().map(LaidRing::laid_from).collect();
        assert_eq!(from, vec![Some(0), None]);
        assert!(LaidRing::spaced_anew(&given, &turned.laid));
        // The L's tabs stand at the mirror of where they were laid.
        let now = middles(&turned);
        let l_tabs = first.tabs[0];
        for q in middles(&first).iter().take(l_tabs).map(|q| mirror(*q)) {
            assert!(now.iter().any(|m| distance(*m, q) < 1e-6), "no tab at {q:?}: {now:?}");
        }
        // Given only the L's: the pentagon's ring is laid from none.
        let only_l = vec![given[0].clone()];
        let some = cut(&[mirrored(&l()), mirrored(&pentagon())], &p, Some(only_l.clone()));
        assert_eq!(some.tabs, turned.tabs);
        assert!(LaidRing::spaced_anew(&only_l, &some.laid));
        // Given the pentagon's alone, with nothing for it to lie along.
        let lost = cut(&[mirrored(&l())], &p, Some(vec![first.laid[1].mapped(mirror)]));
        assert!(LaidRing::spaced_anew(&[first.laid[1].mapped(mirror)], &lost.laid));
        // None given where tabs are asked for.
        let none = cut(&[mirrored(&l()), mirrored(&pentagon())], &p, Some(Vec::new()));
        assert_eq!(none.tabs, anew.tabs);
        assert!(none.tabs.iter().all(|&n| n > 0));
        assert!(LaidRing::spaced_anew(&[], &none.laid));
        let square: Ring = vec![[40.0, 30.0], [43.0, 30.0], [43.0, 33.0], [40.0, 33.0]];
        let short = cut(&[square], &p, Some(Vec::new()));
        assert_eq!(short.short, vec![true]);
        assert!(!LaidRing::spaced_anew(&[], &short.laid));
    }

    /// Two outlines on each other, a shape drawn twice, each given a ring
    /// with tabs of its own (spaced 25 and 18 apart): each outline takes
    /// one, the first given the first outline where they are as near, and
    /// the other the next; with the outlines 0.03 mm apart and the second
    /// ring given 0.01 mm off the first outline and 0.02 mm off the second,
    /// it still takes the second. The same twice.
    #[test]
    fn outlines_on_each_other_each_take_a_ring_given_of_their_own() {
        let p = params();
        let spaced = |spacing: f64| ProfileParams { tabs: Some(Tabs { spacing, ..p.tabs.unwrap() }), ..p.clone() };
        let (a, b) = (cut(&[l()], &spaced(25.0), None), cut(&[l()], &spaced(18.0), None));
        assert_ne!(a.tabs, b.tabs);
        let (ring_a, ring_b) = (a.laid[0].mapped(mirror), b.laid[0].mapped(mirror));
        let shifted = |ring: &Ring, dx: f64| -> Ring { ring.iter().map(|q| [q[0] + dx, q[1]]).collect() };
        for (dx, given_dx) in [(0.0, 0.0), (0.03, 0.01)] {
            let outlines = [mirrored(&l()), shifted(&mirrored(&l()), dx)];
            let given = vec![ring_a.clone(), ring_b.mapped(|q| [q[0] + given_dx, q[1]])];
            let turned = cut(&outlines, &p, Some(given.clone()));
            let from: Vec<Option<usize>> = turned.laid.iter().map(LaidRing::laid_from).collect();
            assert_eq!(from, vec![Some(0), Some(1)], "{dx}");
            assert!(!LaidRing::spaced_anew(&given, &turned.laid), "{dx}");
            // Each outline's tabs as laid are those of its own ring given,
            // where they stood. (What the other cuts over them is not the
            // matter here: the outlines lie on each other.)
            for (laid, own) in turned.laid.iter().zip(&given) {
                assert_eq!(laid.tabs.len(), own.tabs.len(), "{dx}");
                for (q, long) in &own.tabs {
                    let found = laid.tabs.iter().any(|(m, l)| distance(*m, *q) < 0.05 && (l - long).abs() < 1e-6);
                    assert!(found, "{dx}: no tab at {q:?}: {:?}", laid.tabs);
                }
            }
            assert_eq!(cut(&outlines, &p, Some(given.clone())), turned, "{dx}");
        }
        // Given the other way round, on outlines on each other: the first
        // outline takes the first given.
        let turned = cut(&[mirrored(&l()), mirrored(&l())], &p, Some(vec![ring_b.clone(), ring_a.clone()]));
        let count: Vec<usize> = turned.laid.iter().map(|ring| ring.tabs.len()).collect();
        assert_eq!(count, vec![ring_b.tabs.len(), ring_a.tabs.len()]);
    }

    /// A ring given that lies on an outline all round but for a bump of 1 mm
    /// over a few of its many points is not that outline, though the mean
    /// of its points' distances is small: its tabs are spaced anew, and said.
    #[test]
    fn a_ring_given_is_not_taken_for_an_outline_it_leaves_on_a_stretch() {
        let p = params();
        let circle = |bump: bool| -> Ring {
            (0..256)
                .map(|k| {
                    let t = k as f64 / 256.0 * std::f64::consts::TAU;
                    let r = if bump && (100..104).contains(&k) { 21.0 } else { 20.0 };
                    [50.0 + r * t.cos(), 50.0 + r * t.sin()]
                })
                .collect()
        };
        let first = cut(&[circle(false)], &p, None);
        assert!(first.laid[0].has_tabs());
        let near = cut(&[circle(false)], &p, Some(first.laid.clone()));
        assert_eq!(near.laid[0].laid_from(), Some(0));
        let bumped = cut(&[circle(true)], &p, Some(first.laid.clone()));
        assert_eq!(bumped.laid[0].laid_from(), None);
        assert!(bumped.tabs[0] > 0);
        assert!(LaidRing::spaced_anew(&first.laid, &bumped.laid));
    }
}
