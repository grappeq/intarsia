//! Where the passes of a V lie across a thread's groove, by the thread's numbers.
//!
//! - **One right against each flank** at the root, and between them so many that no more stands
//!   there than asked.
//! - **Up the flanks** for a V sharper than they are, each so far over the one before that no more
//!   stands on the flank than asked, square to it.
//! - **A tip wider than the root** goes once, on the groove's middle, as low as both flanks let it.
//!
//! **What a V cuts along a helix is wider than itself**: with the bar turned a little on, its
//! middle is a little further along, and it meets the same line of the bar from the side. So a pass
//! is laid by what it cuts over all of that ([`Across::reach`]), at every height up to the peg's skin.
//! At 8 starts of M3 that is 0.02 mm to each side, at one start next to nothing.

use std::f64::consts::TAU;

use crate::screws::Screw;
use crate::sim::ToolProfile;

/// How much of the pitch a ridge at the root may be high: a nut's crests come no nearer to the
/// root than 0.0722 of it.
const NUT_ROOM: f64 = 0.07;
/// Two flank passes nearer to one another than this are one, on the groove's middle, mm.
const ONE: f64 = 0.002;
/// At how many heights from its tip to the peg's skin a pass is held against the flanks.
const HEIGHTS: usize = 24;
/// A pass up a flank no more than this under the skin takes nothing, mm.
const SKIN: f64 = 0.002;

/// A pass: how far along the bar the V's middle is from the groove's, and how low its tip goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Pass {
    pub(super) aside: f64,
    pub(super) low: f64,
}

/// A groove across, from its root up to the skin of the peg, and the V that cuts it.
pub(super) struct Across<'a> {
    pub(super) screw: &'a Screw,
    /// How far out the peg reaches from the axis.
    pub(super) skin: f64,
    /// The V: its underside alone counts.
    pub(super) mill: &'a ToolProfile,
}

impl Across<'_> {
    /// Half the groove's width along the bar, so far from the axis.
    pub(super) fn half(&self, out: f64) -> f64 {
        self.screw.wide_at(2.0 * out) / 2.0
    }

    /// How far to one side along the bar the V cuts, its tip at `low`, what is `out` from the axis.
    fn reach(&self, low: f64, out: f64) -> f64 {
        let ToolProfile { radius, tip_radius, slope, .. } = *self.mill;
        let on = self.screw.lead() / TAU;
        // With the bar turned on by so much, in radians.
        let at = |turned: f64| {
            let (sin, cos) = turned.sin_cos();
            let wide = (tip_radius + (out * cos - low) / slope).min(radius);
            let left = wide * wide - (out * sin).powi(2);
            if out * cos < low || left < 0.0 { f64::NEG_INFINITY } else { on * turned + left.sqrt() }
        };
        // It rises to one highest place and falls again. Past the last turn at which it is over
        // the line at all there is nothing: that is found by halves first.
        let (mut there, mut gone) = (0.0, 1.0);
        for _ in 0..40 {
            let half = (there + gone) / 2.0;
            if at(half).is_finite() { there = half } else { gone = half }
        }
        let (mut from, mut to) = (0.0, there);
        for _ in 0..60 {
            let [a, b] = [from + (to - from) / 3.0, to - (to - from) / 3.0];
            if at(a) < at(b) { from = a } else { to = b }
        }
        at(0.0).max(at((from + to) / 2.0)).max(at(there))
    }

    /// How far aside of the groove's middle the V may go with its tip at `low`, and cut into no
    /// flank. Under 0 where it is too wide to be there at all.
    pub(super) fn aside(&self, low: f64) -> f64 {
        let out = |k: usize| low + (self.skin - low) * k as f64 / HEIGHTS as f64;
        (0..=HEIGHTS).map(out).map(|out| self.half(out) - self.reach(low, out)).fold(f64::INFINITY, f64::min)
    }

    /// The lowest the V's tip comes in the groove: its root, or for a tip wider than that where it
    /// rests on both flanks.
    pub(super) fn lowest(&self) -> f64 {
        let root = self.screw.root() / 2.0;
        if self.aside(root) >= 0.0 {
            return root;
        }
        let (mut wide, mut fits) = (root, self.skin);
        for _ in 0..40 {
            let half = (wide + fits) / 2.0;
            if self.aside(half) >= 0.0 { fits = half } else { wide = half }
        }
        fits
    }

    /// The passes, with no more than `ridge` between them: the lowest first, those nearest to the
    /// middle before the others.
    pub(super) fn passes(&self, ridge: f64) -> Vec<Pass> {
        let ToolProfile { tip_radius, slope, .. } = *self.mill;
        let low = self.lowest();
        let aside = self.aside(low).max(0.0);
        let mut out = if 2.0 * aside <= ONE {
            vec![Pass { aside: 0.0, low }]
        } else {
            let stands = ridge.min(NUT_ROOM * self.screw.thread.pitch);
            let count = (2.0 * aside / (2.0 * tip_radius + 2.0 * stands / slope) - 1e-9).ceil().max(1.0) as usize;
            let mut at: Vec<f64> = (0..=count).map(|k| aside * (2.0 * k as f64 / count as f64 - 1.0)).collect();
            at.sort_by(|a, b| a.abs().total_cmp(&b.abs()).then(a.total_cmp(b)));
            at.into_iter().map(|aside| Pass { aside, low }).collect()
        };
        // How much further from a flank the V's own side is for each mm up from its tip, along the
        // bar, and what is so far from it along the bar is so far square to it.
        let steep = crate::screws::FLANKS.to_radians().tan();
        let (opens, square) = (1.0 / steep - 1.0 / slope, crate::screws::FLANKS.to_radians().sin());
        if opens <= 1e-9 {
            return out;
        }
        // The V's own side and the flat of the next one's tip leave a corner. Where they do not
        // meet, the other side of that one leaves a peak between the two.
        let (flat, wide) = (2.0 * tip_radius, ridge / square);
        let gap = if wide <= flat { wide } else { flat + (wide - flat) / ((1.0 + slope / steep) / 2.0) };
        let mut low = low;
        while (self.skin - low) * opens * square > ridge && low + gap / opens < self.skin - SKIN {
            low += gap / opens;
            let aside = self.aside(low).max(0.0);
            out.extend([-aside, aside].map(|aside| Pass { aside, low }));
        }
        out
    }
}
