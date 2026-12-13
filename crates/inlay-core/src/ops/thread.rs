//! A thread mill's way round one hole, one pass of it, as the thread
//! milling plan's path says (`docs/design/thread-milling-plan.md`).
//!
//! The spindle turns clockwise, and a tool going counter-clockwise round
//! the inside of a hole climbs: every arc here is counter-clockwise (`G3`).
//! The hand of the thread decides only which way the tool goes along the
//! hole: up, from the bottom, for a right-hand thread; down, from the top,
//! for a left-hand one.
//!
//! A pass of a right-hand thread, from the hole's centre at the bottom:
//!
//! - **Lead in**: half a circle from the centre out to the wall, rising a
//!   quarter of the pitch, so that the tool meets the wall along it and
//!   already climbing.
//! - **The helix**: half turns round the hole's centre, each rising half the
//!   pitch, as many as bring the tool's end to the top or above.
//! - **Lead out**: half a circle back to the centre, rising a quarter more.
//!
//! A left-hand thread is the same, turned over: lead in at the top, the
//! helix going down, lead out at the bottom.
//!
//! Half turns keep every arc clear of a whole circle, which the app's own
//! reader takes an arc with the same start and end to be. Every pass of a
//! hole begins at the same height at the same place on its circle, so that
//! the passes of a hole cut one thread, whatever their radius.

use crate::project::Hand;
use crate::toolpath::{PathBuilder, P3};

/// The fewest half turns a helix has: one whole turn.
pub const FEWEST_HALF_TURNS: usize = 2;

/// One pass of a thread mill round one hole.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Helix {
    /// The hole's centre.
    pub at: [f64; 2],
    /// The radius of the circle the tool's centre runs on in this pass.
    pub radius: f64,
    pub pitch: f64,
    /// Where the tool's end is lowest, mm, below 0 into the stock.
    pub bottom: f64,
    /// Half turns of the helix, from [`half_turns`].
    pub half_turns: usize,
    pub hand: Hand,
}

/// How many half turns take the tool's end from a quarter of the pitch
/// above `bottom`, where the lead in leaves it, to `top` or above, half a
/// pitch at a time: so that the teeth run out of the top of the hole. At
/// least [`FEWEST_HALF_TURNS`].
pub fn half_turns(bottom: f64, top: f64, pitch: f64) -> usize {
    let rise = top - (bottom + pitch / 4.0);
    let half = pitch / 2.0;
    ((rise / half - 1e-9).ceil().max(0.0) as usize).max(FEWEST_HALF_TURNS)
}

impl Helix {
    /// How high the tool's end goes: a quarter of the pitch for each lead
    /// and half of it for each half turn, above the bottom.
    pub fn top(&self) -> f64 {
        self.bottom + self.pitch / 2.0 + self.half_turns as f64 * self.pitch / 2.0
    }

    /// Where the pass begins, at the hole's centre: at the bottom for a
    /// right-hand thread, at the top for a left-hand one.
    pub fn start(&self) -> P3 {
        let z = match self.hand {
            Hand::Right => self.bottom,
            Hand::Left => self.top(),
        };
        [self.at[0], self.at[1], z]
    }

    /// Where the pass ends, at the hole's centre again: at the top for a
    /// right-hand thread, at the bottom for a left-hand one.
    pub fn end(&self) -> P3 {
        let z = match self.hand {
            Hand::Right => self.top(),
            Hand::Left => self.bottom,
        };
        [self.at[0], self.at[1], z]
    }

    /// The arcs of the pass from [`Helix::start`], each as where it ends
    /// and its centre, all counter-clockwise: the lead in, the half turns
    /// of the helix, the lead out.
    pub fn arcs(&self) -> Vec<(P3, [f64; 2])> {
        let [cx, cy] = self.at;
        let r = self.radius;
        let p = self.pitch;
        let start = self.start()[2];
        // Up for a right-hand thread, down for a left-hand one.
        let way = match self.hand {
            Hand::Right => 1.0,
            Hand::Left => -1.0,
        };
        let mut arcs = Vec::with_capacity(self.half_turns + 2);
        // Out to the wall at angle 0, round a centre halfway there.
        arcs.push(([cx + r, cy, start + way * p / 4.0], [cx + r / 2.0, cy]));
        let mut x = cx + r;
        for k in 1..=self.half_turns {
            x = if k % 2 == 0 { cx + r } else { cx - r };
            let z = start + way * (p / 4.0 + k as f64 * p / 2.0);
            arcs.push(([x, cy, z], [cx, cy]));
        }
        // Back to the centre, round a centre halfway there.
        arcs.push(([cx, cy, self.end()[2]], [(x + cx) / 2.0, cy]));
        arcs
    }

    /// Says the pass's arcs on `path`, from [`Helix::start`], where the
    /// tool has to be, at `feed`.
    pub fn cut(&self, path: &mut PathBuilder, feed: f64) {
        for (to, center) in self.arcs() {
            path.arc_to(to, center, false, feed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolpath::Move;
    use std::f64::consts::TAU;

    fn m4(hand: Hand) -> Helix {
        Helix {
            at: [20.0, 15.0],
            radius: 0.425,
            pitch: 0.7,
            bottom: -5.0,
            half_turns: half_turns(-5.0, 0.0, 0.7),
            hand,
        }
    }

    #[test]
    fn the_plans_m4_has_fourteen_half_turns() {
        let helix = m4(Hand::Right);
        assert_eq!(helix.half_turns, 14);
        let arcs = helix.arcs();
        assert_eq!(arcs.len(), 16);
        let near = |a: P3, b: P3| a.iter().zip(b).all(|(p, q)| (p - q).abs() < 1e-9);
        assert!(near(arcs[0].0, [20.425, 15.0, -4.825]));
        assert_eq!(arcs[0].1, [20.2125, 15.0]);
        assert!(near(arcs[1].0, [19.575, 15.0, -4.475]));
        assert!(near(arcs[2].0, [20.425, 15.0, -4.125]));
        assert!(near(arcs[14].0, [20.425, 15.0, 0.075]));
        assert!(near(arcs[15].0, [20.0, 15.0, 0.25]));
        assert!((arcs[15].1[0] - 20.2125).abs() < 1e-9);
        assert!((helix.top() - 0.25).abs() < 1e-9);
    }

    #[test]
    fn half_turns_reach_the_top_and_never_fewer_than_a_whole_turn() {
        // Exactly at the top is enough; a hair below wants one more.
        assert_eq!(half_turns(-0.875, 0.0, 0.5), 3);
        assert_eq!(half_turns(-1.125, 0.0, 0.5), 4);
        assert_eq!(half_turns(-1.1251, 0.0, 0.5), 5);
        assert_eq!(half_turns(-0.3, 0.0, 0.5), FEWEST_HALF_TURNS);
        for (bottom, top, pitch) in [(-5.0, 0.0, 0.7), (-12.3, -2.0, 1.25), (-3.0, -1.0, 0.3)] {
            let helix = Helix {
                bottom,
                pitch,
                half_turns: half_turns(bottom, top, pitch),
                ..m4(Hand::Right)
            };
            let last = helix.arcs()[helix.half_turns].0[2];
            assert!(
                last >= top - 1e-9 && last - pitch / 2.0 < top,
                "{last} for {top}"
            );
        }
    }

    /// Every point of a helix lies on the thread's own: at its radius, and
    /// at the height its angle gives, one pitch to a turn, up for a right
    /// hand and down for a left.
    #[test]
    fn the_helix_lies_on_the_threads_own() {
        for hand in [Hand::Right, Hand::Left] {
            let helix = m4(hand);
            let arcs = helix.arcs();
            let first = arcs[0].0;
            let way = if hand == Hand::Right { 1.0 } else { -1.0 };
            let mut turned = 0.0;
            let mut last = first;
            for (to, center) in &arcs[1..=helix.half_turns] {
                assert_eq!(*center, helix.at);
                let r = (to[0] - center[0]).hypot(to[1] - center[1]);
                assert!((r - helix.radius).abs() < 1e-12);
                // Counter-clockwise from the last point.
                let a0 = (last[1] - center[1]).atan2(last[0] - center[0]);
                let a1 = (to[1] - center[1]).atan2(to[0] - center[0]);
                turned += (a1 - a0).rem_euclid(TAU).max(1e-12).min(TAU);
                let along = way * helix.pitch * turned / TAU;
                assert!((to[2] - (first[2] + along)).abs() < 1e-9, "{hand:?} {to:?}");
                last = *to;
            }
            assert!((turned - helix.half_turns as f64 * TAU / 2.0).abs() < 1e-9);
            // The pass ends at the centre, at the other end.
            assert_eq!(arcs.last().unwrap().0, helix.end());
        }
    }

    #[test]
    fn a_left_hand_thread_goes_down_the_same_heights() {
        let right = m4(Hand::Right);
        let left = m4(Hand::Left);
        assert_eq!(right.start()[2], left.end()[2]);
        assert_eq!(right.end()[2], left.start()[2]);
        let heights = |h: &Helix| {
            let mut z: Vec<f64> = h.arcs().iter().map(|(to, _)| to[2]).collect();
            z.push(h.start()[2]);
            z.sort_by(f64::total_cmp);
            z
        };
        for (a, b) in heights(&right).iter().zip(heights(&left)) {
            assert!((a - b).abs() < 1e-9);
        }
        // Every arc goes down, and no lower than the bottom.
        let mut z = left.start()[2];
        for (to, _) in left.arcs() {
            assert!(to[2] < z && to[2] >= left.bottom - 1e-12);
            z = to[2];
        }
    }

    #[test]
    fn every_arc_is_counter_clockwise_and_none_a_whole_circle() {
        for hand in [Hand::Right, Hand::Left] {
            let helix = m4(hand);
            let mut path = PathBuilder::new(5.0);
            path.rapid_to(helix.at, 1.0);
            path.feed_to(helix.start(), 96.0);
            helix.cut(&mut path, 96.0);
            let moves = path.finish();
            let arcs: Vec<&Move> = moves
                .iter()
                .filter(|m| matches!(m, Move::Arc { .. }))
                .collect();
            assert_eq!(arcs.len(), helix.half_turns + 2);
            let mut from = helix.start();
            for m in arcs {
                let Move::Arc {
                    to,
                    center,
                    clockwise,
                    ..
                } = m
                else {
                    unreachable!()
                };
                assert!(!clockwise);
                assert!((to[0] - from[0]).hypot(to[1] - from[1]) > 1e-6);
                // Start and end on the arc's circle.
                let r0 = (from[0] - center[0]).hypot(from[1] - center[1]);
                let r1 = (to[0] - center[0]).hypot(to[1] - center[1]);
                assert!((r0 - r1).abs() < 1e-12);
                from = *to;
            }
        }
    }
}
