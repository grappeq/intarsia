//! How much a cut takes at once, by the file read back: the bar as lines out from the axis, each
//! with every stretch of it that still stands, cut a little way at a time. The round stock keeps
//! of a line cut through its middle all that is left of it, and [`super::picked_faces_along`]
//! leaves out what is near the rim: neither says it of a sliver. Here it is said by how far
//! within the rim material stands.

use super::lathe_roughed::moves_of;
use super::turning_tasks::Scene;
use super::*;
use crate::around::RoundMove;
use crate::axis::module_of;
use crate::views::Shape;

/// How far apart the lines are along the bar, mm, and how many go round it.
const APART: f64 = 0.1;
const ROUND: usize = 720;
/// How far the mill goes, mm, and the bar turns, degrees, from one time it is asked to the next.
const STEP: [f64; 2] = [0.1, 0.5];
/// Two stretches of a line that meet by no more than this do not, mm: they are kept in fewer digits.
const HAIR: f64 = 1e-3;

/// What stands of the bar.
pub(super) struct Lines {
    from: f64,
    slices: usize,
    /// Of each slice along the bar and each direction, the stretches that stand, from the axis out.
    stands: Vec<Vec<[f32; 2]>>,
}

/// Which way a mill goes over what it cuts: along the bar, across it as when that turns, or down.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Goes {
    Along,
    Across,
    Down,
}

/// A cut that took the most.
#[derive(Debug, Clone, Default)]
pub(super) struct Most {
    pub(super) by: f64,
    /// Its line in the file, where the mill was and how the bar was turned.
    pub(super) line: u32,
    pub(super) at: [f64; 4],
}

impl Lines {
    pub(super) fn of(scene: &Scene, [from, to]: [f64; 2]) -> Lines {
        let thick = scene.p.base.thickness;
        let round = matches!(Shape::of(&scene.p).unwrap(), Shape::Round { .. });
        let long = |degrees: f64| {
            let (sin, cos) = degrees.to_radians().sin_cos();
            // A bar that is not round is as wide as it is thick here.
            if round { thick / 2.0 } else { thick / 2.0 / sin.abs().max(cos.abs()) }
        };
        let slices = ((to - from) / APART).ceil() as usize;
        let one: Vec<Vec<[f32; 2]>> = (0..ROUND).map(|k| vec![[0.0, long(360.0 * k as f64 / ROUND as f64) as f32]]).collect();
        Lines { from, slices, stands: (0..slices).flat_map(|_| one.iter().cloned()).collect() }
    }

    /// Cuts what is under a mill of radius `r` at `at`, and says how high over it that stood, of what is
    /// further than each of `within` inside the rim to the sides of the way it goes.
    fn cut(&mut self, [x, y, z]: [f64; 3], angle: f64, r: f64, goes: Goes, within: &[f64], most: &mut [f64]) {
        let slice = |x: f64| ((x - self.from) / APART - 0.5).clamp(0.0, self.slices as f64) as usize;
        let ways: Vec<[f64; 2]> = (0..ROUND).map(|k| (360.0 * k as f64 / ROUND as f64 - angle).to_radians().sin_cos().into()).collect();
        for i in slice(x - r)..(slice(x + r) + 2).min(self.slices) {
            let off = self.from + (i as f64 + 0.5) * APART - x;
            if off.abs() >= r {
                continue;
            }
            // From where to where on a line it is under the mill, so far inside its sides.
            let under = |[sin, cos]: [f64; 2], by: f64| {
                let half = match goes {
                    Goes::Along => (r * r - off * off).sqrt().min(r - by),
                    Goes::Across if off.abs() > r - by => 0.0,
                    Goes::Across => (r * r - off * off).sqrt(),
                    Goes::Down => ((r - by).powi(2) - off * off).max(0.0).sqrt(),
                };
                if half == 0.0 || cos <= 1e-6 && z >= 0.0 {
                    return None;
                }
                let up = (z / cos).max(0.0);
                let side = if sin.abs() < 1e-9 {
                    if y.abs() > half { return None } else { [0.0, f64::INFINITY] }
                } else {
                    let ends = [(y - half) / sin, (y + half) / sin];
                    [ends[0].min(ends[1]), ends[0].max(ends[1])]
                };
                let ends = [up.max(side[0]), side[1]];
                (ends[0] < ends[1]).then_some(ends)
            };
            for (way, stands) in ways.iter().zip(&mut self.stands[i * ROUND..(i + 1) * ROUND]) {
                let Some([low, high]) = under(*way, 0.0) else { continue };
                if !stands.iter().any(|[a, b]| f64::from(*b) > low + HAIR && f64::from(*a) < high - HAIR) {
                    continue;
                }
                for (by, most) in within.iter().zip(&mut *most) {
                    let Some([low, high]) = under(*way, *by) else { continue };
                    let top = stands.iter().filter(|[a, b]| f64::from(*b) > low + HAIR && f64::from(*a) < high - HAIR).map(|[_, b]| f64::from(*b).min(high)).fold(f64::NEG_INFINITY, f64::max);
                    *most = most.max(top * way[1] - z);
                }
                let mut out = Vec::with_capacity(stands.len() + 1);
                for [a, b] in stands.iter().copied() {
                    let (low, high) = (low as f32, high as f32);
                    if b <= low || a >= high {
                        out.push([a, b]);
                        continue;
                    }
                    out.extend([[a, low], [high, b]].into_iter().filter(|[a, b]| b - a > 1e-4));
                }
                *stands = out;
            }
        }
    }
}

/// The most that one move straight down takes, or one down that goes no further than `within` to the
/// side, of what is further than that inside the rim.
pub(super) fn straight_down(scene: &Scene, file: &Built, along: [f64; 2], within: f64) -> Most {
    let mut lines = Lines::of(scene, along);
    let mut out = Most::default();
    for m in moves_of(&scene.p, file, module_of(&scene.p).a_sign).iter().filter(|m| !m.rapid) {
        let (from, to, turned) = (m.stroke.from, m.stroke.to, m.stroke.turned);
        let r = file.program.tools.iter().find(|t| t.number == m.tool).unwrap().tool.diameter / 2.0;
        let down = to[2] < from[2] && (0..2).all(|k| (to[k] - from[k]).abs() <= within) && turned[0] == turned[1];
        let count = if down { 1 } else { (((to[0] - from[0]).hypot(to[1] - from[1]) / STEP[0]).max((turned[1] - turned[0]).abs() / STEP[1])).ceil().max(1.0) as usize };
        for i in 1..=count {
            let t = i as f64 / count as f64;
            let at = [0, 1, 2].map(|k| from[k] + (to[k] - from[k]) * t);
            let angle = turned[0] + (turned[1] - turned[0]) * t;
            let mut most = [0.0];
            lines.cut(at, angle, r, Goes::Down, &[within], &mut most);
            if down && most[0] > out.by {
                out = Most { by: most[0], line: m.line, at: [at[0], at[1], at[2], angle] };
            }
        }
    }
    out
}

/// The most over `enough` that the file takes at once, up from the mill's underside, of what is
/// wider than each of `within`, to the side of the way the mill goes and along that; and how often.
pub(super) fn taken(scene: &Scene, file: &Built, along: [f64; 2], within: &[f64], enough: f64) -> Vec<(Most, usize)> {
    taken_by(scene, file, None, along, within, enough)
}

/// The same of the cuts of one mill alone, by its number, on what the others leave it.
pub(super) fn taken_by(scene: &Scene, file: &Built, mill: Option<u32>, along: [f64; 2], within: &[f64], enough: f64) -> Vec<(Most, usize)> {
    let mut lines = Lines::of(scene, along);
    let mut out = vec![(Most::default(), 0); within.len()];
    // How far on through more than enough the mill has gone.
    let mut went = vec![0.0; within.len()];
    let radius = |m: &RoundMove| file.program.tools.iter().find(|t| t.number == m.tool).unwrap().tool.diameter / 2.0;
    for m in moves_of(&scene.p, file, module_of(&scene.p).a_sign).iter().filter(|m| !m.rapid) {
        let (from, to, turned) = (m.stroke.from, m.stroke.to, m.stroke.turned);
        let long = (0..3).map(|k| (to[k] - from[k]).powi(2)).sum::<f64>().sqrt();
        let count = (long / STEP[0]).max((turned[1] - turned[0]).abs() / STEP[1]).ceil().max(1.0) as usize;
        let round = (to[1] - from[1]).abs().max((turned[1] - turned[0]).abs().to_radians() * to[2].max(1.0));
        let goes = if (to[0] - from[0]).abs() > round { Goes::Along } else if round > 0.0 { Goes::Across } else { Goes::Down };
        for i in 1..=count {
            let t = i as f64 / count as f64;
            let at = [0, 1, 2].map(|k| from[k] + (to[k] - from[k]) * t);
            let angle = turned[0] + (turned[1] - turned[0]) * t;
            let mut most = vec![0.0; within.len()];
            lines.cut(at, angle, radius(m), goes, within, &mut most);
            for (((by, out), went), within) in most.into_iter().zip(&mut out).zip(&mut went).zip(within) {
                if by <= enough || mill.is_some_and(|mill| mill != m.tool) {
                    *went = 0.0;
                    continue;
                }
                let before = *went;
                *went += if goes == Goes::Down { 1.0 } else { long.max(round) / count as f64 };
                if *went <= *within {
                    continue;
                }
                out.1 += usize::from(before <= *within);
                if by > out.0.by {
                    out.0 = Most { by, line: m.line, at: [at[0], at[1], at[2], angle] };
                }
            }
        }
    }
    out
}
