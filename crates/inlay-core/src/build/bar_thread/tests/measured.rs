//! What a file cuts, worked out anew from its moves and from the shape of its cutter alone, and a
//! thread's own shape to hold that against.

use std::f64::consts::TAU;

use super::super::lathe_roughed::moves_of;
use super::*;
use crate::axis::module_of;

/// How far the bar turns and the cutter goes in one piece of a move at the most, degrees and mm.
const TURNED: f64 = 1.0;
const APART: f64 = 0.05;
/// The pieces are kept by the direction that is up in them, so many to the turn.
const KEPT: usize = 180;

/// A V at an instant: where its middle is along the bar from the part's low end, how high its
/// tip is, and the direction of the bar that is up, in turns as they are counted from the back.
#[derive(Debug, Clone, Copy)]
struct At {
    x: f64,
    low: f64,
    up: f64,
}

/// The cutter's shape: half its tip, half its width, how far it rises for each mm between.
pub(super) struct Cut {
    kept: Vec<Vec<[At; 2]>>,
    /// The lowest the tip goes.
    lowest: f64,
    tip: f64,
    radius: f64,
    slope: f64,
}

impl Cut {
    pub(super) fn of(scene: &Scene, file: &Built) -> Cut {
        let tool = &file.program.tools[0].tool;
        let mut kept = vec![Vec::new(); KEPT];
        let mut lowest = f64::INFINITY;
        for m in moves_of(&scene.p, file, module_of(&scene.p).a_sign).iter().filter(|m| !m.rapid) {
            let ([x0, y0, z0], [x1, y1, z1], [a0, a1]) = (m.stroke.from, m.stroke.to, m.stroke.turned);
            assert!(y0.abs() < 1e-9 && y1.abs() < 1e-9, "a cutter beside the axis");
            let count = ((a1 - a0).abs() / TURNED).max((x1 - x0).hypot(z1 - z0) / APART).ceil().max(1.0) as usize;
            let at = |i: usize| {
                let at = |a: f64, b: f64| a + (b - a) * i as f64 / count as f64;
                At { x: at(x0, x1) - LOW, low: at(z0, z1), up: (90.0 - at(a0, a1)) / 360.0 }
            };
            for piece in (0..count).map(|i| [at(i), at(i + 1)]) {
                lowest = piece.iter().fold(lowest, |low, at| low.min(at.low));
                kept[(piece[0].up.rem_euclid(1.0) * KEPT as f64) as usize % KEPT].push(piece);
            }
        }
        for pieces in &mut kept {
            pieces.sort_by(|a, b| a[0].x.total_cmp(&b[0].x));
        }
        Cut { kept, lowest, tip: tool.tip_diameter.unwrap() / 2.0, radius: tool.diameter / 2.0, slope: 1.0 / (tool.tip_angle.unwrap().to_radians() / 2.0).tan() }
    }

    /// How far from the axis the bar stands `x` from the part's low end, `round` turns on from its
    /// back towards its top, where it stood so high before.
    pub(super) fn stands(&self, x: f64, round: f64, before: f64) -> f64 {
        if before <= self.lowest {
            return before;
        }
        // The furthest from its middle that the V cuts anything so far out.
        let reach = (self.tip + (before - self.lowest) / self.slope).min(self.radius) + APART;
        let aside = ((reach / self.lowest).min(1.0).asin() / TAU * KEPT as f64).ceil() as i64 + 1;
        let middle = (round * KEPT as f64).floor() as i64;
        let mut out = before;
        for k in (middle - aside..=middle + aside).take(KEPT) {
            let pieces = &self.kept[k.rem_euclid(KEPT as i64) as usize];
            let near = |x: f64| pieces.partition_point(|piece| piece[0].x < x);
            for [a, b] in &pieces[near(x - reach)..near(x + reach)] {
                // Where the line of the bar is from the V's middle, along the bar and across it.
                let off = |at: &At| ((round - at.up) - (round - a.up).round()) * TAU;
                let from = |at: &At| [x - at.x, out * off(at).sin()];
                let ([p, q], [r, s]) = (from(a), from(b));
                let long = (r - p).powi(2) + (s - q).powi(2);
                let nearest = if long > 0.0 { (-(p * (r - p) + q * (s - q)) / long).clamp(0.0, 1.0) } else { 0.0 };
                for t in [0.0, nearest, 1.0] {
                    let at = At { x: a.x + (b.x - a.x) * t, low: a.low + (b.low - a.low) * t, up: a.up + (b.up - a.up) * t };
                    let (sin, cos) = off(&at).sin_cos();
                    let is_cut = |out: f64| {
                        let beside = (x - at.x).hypot(out * sin);
                        cos > 0.0 && beside <= self.radius && out * cos >= at.low + (beside - self.tip).max(0.0) * self.slope
                    };
                    if !is_cut(out) {
                        continue;
                    }
                    let (mut stands, mut gone) = (0.0, out);
                    for _ in 0..30 {
                        let half = (stands + gone) / 2.0;
                        if is_cut(half) { gone = half } else { stands = half }
                    }
                    out = gone;
                }
            }
        }
        out
    }
}

/// A thread as it is to come out, mm across: at its flanks, where the groove is half a pitch
/// wide, and at its root.
#[derive(Debug, Clone, Copy)]
pub(super) struct Is {
    pub(super) flanks: f64,
    pub(super) root: f64,
    pub(super) pitch: f64,
    pub(super) starts: u32,
    /// 1 for a right hand.
    pub(super) hand: f64,
}

/// M6 as a bought screw: 5.212 to 5.324 at the flanks by the table of class 6g, and by its own
/// numbers 5.350 there and 4.773 at the root.
pub(super) const M6: Is = Is { flanks: 5.268, root: 4.691, pitch: 1.0, starts: 1, hand: 1.0 };

impl Is {
    /// How far from the axis it is there, with no crest.
    pub(super) fn at(&self, x: f64, round: f64) -> f64 {
        let off = x - self.hand * round * self.pitch * f64::from(self.starts);
        let off = off - (off / self.pitch).round() * self.pitch;
        ((self.flanks / 2.0) + (off.abs() - self.pitch / 4.0) * 3f64.sqrt()).max(self.root / 2.0)
    }

    /// How much is cut too deep and how much stays, at the most, from one place of the part to
    /// another all round it, which stood as far out as `before` says.
    pub(super) fn off(&self, cut: &Cut, [from, to]: [f64; 2], before: impl Fn(f64) -> f64) -> [f64; 2] {
        let mut most = [0.0f64; 2];
        for k in 0..12 {
            // Not at the quarters alone, where triangles and rounded angles are at their best.
            let round = (f64::from(k) + 0.37) / 12.0;
            for i in 0..=((to - from) / 0.0173) as usize {
                let x = from + 0.0173 * i as f64;
                let (is, wanted) = (cut.stands(x, round, before(x)), self.at(x, round).min(before(x)));
                most = [most[0].max(wanted - is), most[1].max(is - wanted)];
            }
        }
        most
    }

    /// The middles of the groove along the line `round`, and how wide it is there at the flanks.
    pub(super) fn grooves(&self, cut: &Cut, [from, to]: [f64; 2], round: f64) -> Vec<[f64; 2]> {
        let under = |x: f64| cut.stands(x, round, f64::from(20)) < self.flanks / 2.0;
        let edge = |mut out: f64, mut within: f64| {
            for _ in 0..30 {
                let half = (out + within) / 2.0;
                if under(half) { within = half } else { out = half }
            }
            within
        };
        let step = self.pitch / 50.0;
        let places: Vec<f64> = (0..=((to - from) / step) as usize).map(|i| from + step * i as f64).collect();
        let (mut begins, mut out) = (None, Vec::new());
        for w in places.windows(2) {
            match (under(w[0]), under(w[1])) {
                (false, true) => begins = Some(edge(w[0], w[1])),
                (true, false) => out.extend(begins.take().map(|begins| {
                    let ends = edge(w[1], w[0]);
                    [(begins + ends) / 2.0, ends - begins]
                })),
                _ => {}
            }
        }
        out
    }
}

impl Cut {
    /// How far a place of this cut is off the nearest one of another at the most, mm: along the bar,
    /// up, and round the bar `out` from its axis: of its places over a part so `long`
    /// where the tip is under that, and so in the thread.
    pub(super) fn off(&self, other: &Cut, out: f64, long: f64) -> f64 {
        let mut most = 0.0f64;
        for (k, pieces) in self.kept.iter().enumerate() {
            let near: Vec<&[At; 2]> = [KEPT - 1, 0, 1].iter().flat_map(|by| &other.kept[(k + by) % KEPT]).collect();
            for at in pieces.iter().map(|piece| piece[0]).filter(|at| at.low < out && (0.0..=long).contains(&at.x)) {
                let point = |to: &At| [to.x - at.x, to.low - at.low, ((to.up - at.up) - (to.up - at.up).round()) * TAU * out];
                let off = near.iter().filter(|piece| (piece[0].x - at.x).abs() < 1.0).map(|[a, b]| {
                    let (a, b) = (point(a), point(b));
                    let way = [0, 1, 2].map(|k| b[k] - a[k]);
                    let square: f64 = way.iter().map(|v| v * v).sum();
                    let share = if square > 0.0 { (-(0..3).map(|k| a[k] * way[k]).sum::<f64>() / square).clamp(0.0, 1.0) } else { 0.0 };
                    (0..3).map(|k| (a[k] + way[k] * share).powi(2)).sum::<f64>()
                });
                most = most.max(off.fold(f64::INFINITY, f64::min));
            }
        }
        most.sqrt()
    }
}
